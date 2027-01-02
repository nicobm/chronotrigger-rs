//! `tech_screen.c`: the technique screen itself: drawing and leaving it, and
//! the hand on the list of techniques.

use crate::video::picture::VideoResources;
use crate::data::tables::items::TechniqueRecord;
use crate::data::tables::text::NAME_ROW;
use crate::menu::bag_items::menu_copy_chosen_member;
use crate::menu::pad_cursor::{menu_cursor_show, menu_list_edge};
use crate::menu::picture_transfers::{menu_build_window_shading, menu_shifts_off};
use crate::menu::tech_known::{
    menu_tech_explain, menu_tech_list_write, menu_tech_show_mark, menu_tech_write_row, TechHost,
};
use crate::menu::tech_lists::{
    first_tech_of, TECH_BAR_POSITIONS, TECH_LINES_PANEL, TECH_LINES_SCREEN,
    TECH_MEMBER_PLACES, TECH_ROWS_IN_SIGHT, TRIPLES_WITH_STONES,
};
use crate::menu::tech_members::{
    menu_tech_draw_members, menu_tech_panels_rest, menu_tech_show_partners, LIST_TECH_CHOOSE,
    LIST_TECH_CLOSED, LIST_TECH_SCREEN,
};
use crate::menu::text_codes::MenuTextState;
use crate::menu::tile_blocks::menu_text_line_attributes;
use crate::menu::list_slide::{menu_list_slide_end, menu_list_slide_show, menu_list_slide_start};
use crate::menu::{
    menu_at, menu_colours, menu_show, MenuPart, MenuState, NO_ROW, PRESSED_DOWN, SHIFTS_SECOND,
    SHIFTS_THIRD,
};
use crate::system::flow::{flow_done, flow_wait, Flow, FlowChain};
use crate::system::game::{Game, PARTY, TECH_GROUPS};
use crate::video::picture::Picture;

/// `MenuTechMarkKind`: marks which kind of technique the list shows.
pub fn menu_tech_mark_kind(state: &mut MenuState, text: &MenuTextState) {
    const COLUMN: usize = 18;
    const ROW: usize = 3;
    const WIDTH: u8 = 10;
    const SIGN_APART: usize = 4;
    const SIGN_WIDTH: u8 = 2;
    const DULL: u8 = 0x15;
    const BRIGHT: u8 = 0x11;
    let at = menu_at(0, COLUMN, ROW);
    menu_text_line_attributes(state, at, WIDTH, DULL);
    let at = menu_at(0, COLUMN + usize::from(state.tech.tech_kind) * SIGN_APART, ROW);
    menu_text_line_attributes(state, at, SIGN_WIDTH, BRIGHT);
    let _ = text;
}

/// `MenuTechDraw`: draws the techniques' panel for the first screen: the
/// characters and the three kinds.
#[allow(clippy::too_many_arguments)]
pub fn menu_tech_draw(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    picture: &mut Picture,
    second_letter_colours: &[u16],
    low_colours: &[u16],
    technique_colours: &[u16],
    second_technique_colours: &[u16],
    host: &mut dyn TechHost,
) {
    const USABLE: usize = 32;
    const NEXT: usize = 48;
    const SIGNS_BRIGHT: usize = 64;
    const SIGNS_DULL: usize = 80;
    const HALF: usize = 4;
    const WHOLE: usize = 8;
    let last_scroll = text.members_shown_count.saturating_sub(PARTY as u8);
    host.menu_commands_run(state, text, LIST_TECH_SCREEN);
    if state.tech.tech_member_cursor >= text.party_count {
        state.tech.tech_member_cursor = 0;
    }
    if state.tech.tech_member_scroll > last_scroll {
        state.tech.tech_member_scroll = last_scroll;
    }
    host.menu_figure_colours(state, picture, game);
    host.menu_figures_task_start(state);
    menu_tech_draw_members(state, text, game, host);
    menu_tech_mark_kind(state, text);
    for half in (0..WHOLE).step_by(HALF) {
        menu_colours(
            picture,
            USABLE + half,
            second_letter_colours
                .get(half..half + HALF)
                .unwrap_or(&[]),
        );
        menu_colours(
            picture,
            NEXT + half,
            low_colours.get(half..half + HALF).unwrap_or(&[]),
        );
    }
    menu_colours(
        picture,
        SIGNS_BRIGHT,
        technique_colours.get(..WHOLE).unwrap_or(&[]),
    );
    menu_colours(
        picture,
        SIGNS_DULL,
        second_technique_colours.get(..WHOLE).unwrap_or(&[]),
    );
    state.lines_on = TECH_LINES_PANEL;
    menu_build_window_shading(state);
    menu_show(state, MenuPart::Layer1Text, text.jp);
    menu_show(state, MenuPart::Layer2Screen, text.jp);
}

/// `MenuTechClose`: makes the panel out of the technique screen when that is
/// left.
pub fn menu_tech_close(state: &mut MenuState, text: &mut MenuTextState, host: &mut dyn TechHost) {
    state.lines_on = TECH_LINES_PANEL;
    host.menu_figures_task_start(state);
    host.menu_commands_run(state, text, LIST_TECH_CLOSED);
    menu_show(state, MenuPart::Layer1Text, text.jp);
}

/// `MenuTechOpen`: opens the technique screen out of its panel, with the hand
/// on the characters.
pub fn menu_tech_open(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    host: &mut dyn TechHost,
) {
    const WORN: u8 = 0x80;
    host.menu_commands_run(state, text, LIST_TECH_CHOOSE);
    state.cursor.menu_cursor = state
        .tech
        .tech_member_cursor
        .wrapping_add(TECH_MEMBER_PLACES as u8);
    text.place_and_member_before = NO_ROW;
    text.help_text_anew = true;
    state.lines_on = TECH_LINES_SCREEN;
    host.menu_mark_worn_accessories(state, game);
    for n in 0..TRIPLES_WITH_STONES {
        let group = (TECH_GROUPS - TRIPLES_WITH_STONES + n) as u8;
        let technique = usize::from(first_tech_of(group));
        if let Some(slot) = state.tech.tech_known.get_mut(technique) {
            *slot = game
                .accessories_worn
                .get(n)
                .is_some_and(|&worn| worn & WORN != 0);
        }
    }
    menu_shifts_off(state, SHIFTS_SECOND, false);
    menu_shifts_off(state, SHIFTS_SECOND, true);
    menu_shifts_off(state, SHIFTS_THIRD, false);
    menu_shifts_off(state, SHIFTS_THIRD, true);
    menu_tech_panels_rest(state);
    host.menu_start_scroll_bar(state);
    menu_cursor_show(state, picture);
    menu_show(state, MenuPart::Layer2Screen, text.jp);
    menu_show(state, MenuPart::Layer3Screen, text.jp);
}

#[allow(clippy::too_many_arguments)]
fn menu_tech_list_scroll(
    state: &mut MenuState,
    text: &mut MenuTextState,
    technique_names: &[[u8; NAME_ROW]],
    technique_records: &[TechniqueRecord],
    host: &mut dyn TechHost,
) -> bool {
    const LINES_OF_LIST: u8 = 6;
    const FIRST_RUN: u8 = 1;
    const COLUMN: usize = 18;
    const NEW_ROW: usize = 24;
    let down = state.cursor.pressed_directions & PRESSED_DOWN != 0;
    if (down && state.tech.tech_list_scroll >= state.cursor.list_last_top)
        || (!down && state.tech.tech_list_scroll == 0)
    {
        return false;
    }
    state.list_slide.lines = LINES_OF_LIST;
    state.list_slide.first_run = FIRST_RUN;
    state.list_slide.rows = TECH_ROWS_IN_SIGHT as u8;
    let pressed = state.cursor.pressed_directions;
    let mut wait = state.button_repeat_wait;
    menu_list_slide_start(state, pressed, &mut wait);
    state.button_repeat_wait = wait;
    if state.repeat_afresh {
        state.list_slide.frames = 1;
    }
    state.tech.tech_list_scroll = if down {
        state.tech.tech_list_scroll.wrapping_add(1)
    } else {
        state.tech.tech_list_scroll.wrapping_sub(1)
    };
    let row = if down {
        state
            .tech
            .tech_list_scroll
            .wrapping_add(TECH_ROWS_IN_SIGHT as u8 - 1)
    } else {
        state.tech.tech_list_scroll
    };
    let technique = state
        .tech
        .tech_list
        .get(usize::from(row))
        .copied()
        .unwrap_or(0);
    let tech = state.tech.clone();
    menu_tech_write_row(
        state,
        text,
        &tech,
        technique,
        technique_names,
        technique_records,
        menu_at(0, COLUMN, NEW_ROW),
    );
    menu_show(state, MenuPart::Layer1Text, text.jp);
    host.menu_cursor_sound(state);
    true
}

fn glide(state: &mut MenuState) -> bool {
    state.list_slide.distance = state
        .list_slide
        .distance
        .wrapping_add(state.list_slide.step);
    if state.list_slide.step > 0 {
        state.second_hand.scroll_bar_position =
            state.second_hand.scroll_bar_position.wrapping_add(1);
    } else {
        state.second_hand.scroll_bar_position =
            state.second_hand.scroll_bar_position.wrapping_sub(1);
    }
    state.list_slide.frames = state.list_slide.frames.wrapping_sub(1);
    if state.list_slide.frames == 0 {
        menu_list_slide_end(state);
        return false;
    }
    menu_list_slide_show(state);
    true
}

fn draw_at_scroll(
    state: &mut MenuState,
    text: &mut MenuTextState,
    technique_names: &[[u8; NAME_ROW]],
    technique_records: &[TechniqueRecord],
) {
    state.second_hand.scroll_bar_position = state
        .tech
        .tech_list_scroll
        .wrapping_mul(TECH_BAR_POSITIONS as u8);
    let tech = state.tech.clone();
    menu_tech_list_write(state, text, &tech, technique_names, technique_records);
}

#[allow(clippy::too_many_arguments)]
fn finish_list_step(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    resources: &mut VideoResources,
    technique_names: &[[u8; NAME_ROW]],
    technique_records: &[TechniqueRecord],
    technique_groups: &[crate::data::tables::items::TechniqueGroup],
    host: &mut dyn TechHost,
) -> Flow {
    state.tech.tech_first_cursor = state.cursor.menu_cursor;
    if state.cursor.menu_cursor != state.cursor.cursor_before {
        host.menu_cursor_sound(state);
    }
    menu_tech_show_partners(
        state,
        text,
        game,
        technique_records,
        technique_groups,
        host,
    );
    let tech = state.tech.clone();
    menu_tech_explain(state, text, &tech, technique_names, resources, host);
    menu_tech_show_mark(state, text, &tech, host);
    menu_show(state, MenuPart::Layer3Screen, text.jp);
    flow_done()
}

/// `MenuTechListStep`: moves the hand on the list of techniques, behind
/// MenuReadButtons: by pages, by rows, and with the list at its edges.
#[allow(clippy::too_many_arguments)]
pub fn menu_tech_list_step(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    resources: &mut VideoResources,
    technique_names: &[[u8; NAME_ROW]],
    technique_records: &[TechniqueRecord],
    technique_groups: &[crate::data::tables::items::TechniqueGroup],
    host: &mut dyn TechHost,
) -> Flow {
    const MOVE: u16 = 0;
    const GLIDE: u16 = 1;
    let (mut at, keep) = chain.enter::<()>();
    if at == MOVE {
        text.member_row = state.tech.tech_member_row();
        let _ = menu_copy_chosen_member(game, text);
        state.cursor.list_top = state.tech.tech_list_scroll;
        if host.menu_page_list(state) {
            state.tech.tech_list_scroll = state.cursor.list_top;
            draw_at_scroll(state, text, technique_names, technique_records);
        } else {
            let pad_now = state.pad_now;
            let mut repeat = state.repeat_afresh;
            let edge = menu_list_edge(state, pad_now, &mut repeat);
            state.repeat_afresh = repeat;
            if edge
                && menu_tech_list_scroll(state, text, technique_names, technique_records, host)
            {
                at = GLIDE;
            }
        }
    }
    let flow = if at == GLIDE {
        if glide(state) {
            flow_wait()
        } else {
            draw_at_scroll(state, text, technique_names, technique_records);
            finish_list_step(
                state,
                text,
                game,
                resources,
                technique_names,
                technique_records,
                technique_groups,
                host,
            )
        }
    } else {
        finish_list_step(
            state,
            text,
            game,
            resources,
            technique_names,
            technique_records,
            technique_groups,
            host,
        )
    };
    chain.leave(at, keep, flow)
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::items::{TechniqueGroup, TECHNIQUES};
    use crate::menu::text_codes::MenuTextState;
    use crate::menu::MenuState;
    use crate::video::picture::VideoResources;

    struct Host {
        commands: Vec<usize>,
        colours: usize,
        starts: usize,
    }
    impl TechHost for Host {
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
        }
        fn menu_cursor_sound(&mut self, _state: &mut MenuState) {}
        fn menu_name_and_colour(&mut self, _text: &mut MenuTextState) {}
        fn menu_characters_hide(&mut self, _state: &mut MenuState) {}
        fn menu_figure_load(&mut self, _state: &mut MenuState, _picture: &mut Picture, _game: &Game, _slot: u8) {}
        fn menu_figures_task_start(&mut self, _state: &mut MenuState) {
            self.starts += 1;
        }
        fn menu_figure_colours(&mut self, _state: &mut MenuState, _picture: &mut Picture, _game: &Game) {
            self.colours += 1;
        }
        fn menu_mark_worn_accessories(&mut self, _state: &MenuState, _game: &mut crate::system::game::Game) {}
        fn menu_start_scroll_bar(&mut self, _state: &mut MenuState) {}
        fn menu_page_list(&mut self, _state: &mut MenuState) -> bool {
            false
        }
    }

    #[test]
    fn mark_kind_draw_close_open_and_list_step_work() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut picture = Picture::new();
        let mut game = crate::system::game::Game::default();
        let mut text = MenuTextState {
            party_count: 1,
            members_shown_count: 1,
            member_list: [0; crate::system::game::MARCHERS + 1],
            ..MenuTextState::default()
        };
        let names = vec![[0x41; NAME_ROW]; TECHNIQUES];
        let records = vec![TechniqueRecord::default(); TECHNIQUES];
        let groups = vec![TechniqueGroup::default(); 30];
        let mut host = Host {
            commands: Vec::new(),
            colours: 0,
            starts: 0,
        };
        menu_tech_mark_kind(&mut state, &text);
        assert_eq!(state.cell(menu_at(0, 18, 3)).palette, 4);
        menu_tech_open(&mut state, &mut text, &mut game, &mut picture, &mut host);
        assert!(host.commands.contains(&LIST_TECH_CHOOSE));
        assert_eq!(state.lines_on, TECH_LINES_SCREEN);
        menu_tech_draw(
            &mut state,
            &mut text,
            &game,
            &mut picture,
            &[1; 8],
            &[2; 8],
            &[3; 8],
            &[4; 8],
            &mut host,
        );
        assert!(host.commands.contains(&LIST_TECH_SCREEN));
        assert!(host.colours >= 1);
        assert!(host.starts >= 1);
        assert_eq!(state.lines_on, TECH_LINES_PANEL);
        menu_tech_close(&mut state, &mut text, &mut host);
        assert!(host.commands.contains(&LIST_TECH_CLOSED));

        let mut chain = FlowChain::new();
        state.repeat_afresh = false;
        state.cursor.pressed_directions = PRESSED_DOWN | crate::menu::PRESSED_EDGE;
        state.cursor.list_can_scroll = true;
        state.tech.tech_list_scroll = 0;
        state.cursor.list_last_top = 3;
        state.pad_now = 0;
        let flow = menu_tech_list_step(
            &mut chain,
            &mut state,
            &mut text,
            &game,
            &mut resources,
            &names,
            &records,
            &groups,
            &mut host,
        );
        assert_eq!(flow, Flow::Waits);
        assert_eq!(state.tech.tech_list_scroll, 1);
        let _ = LIST_TECH_CLOSED;
    }
}
