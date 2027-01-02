//! `tech_target.c`: using a technique or an item that heals: choosing whom it
//! is for, and the figures that show it.

use crate::video::picture::Picture;
use crate::data::tables::items::TechniqueRecord;
use crate::data::tables::CHARACTERS;
use crate::menu::bag_items::{menu_copy_chosen_member, menu_copy_member};
use crate::menu::picture_transfers::menu_shift_columns;
use crate::menu::tech_known::{menu_tech_cost, TechHost};
use crate::menu::tech_lists::{
    TECH_MEMBER_PLACES, TECH_TARGET_COLUMNS, TECH_TARGET_COLUMN, TECH_TARGET_PLACES,
};
use crate::video::picture::SHOW_1;
use crate::menu::tech_members::{
    menu_tech_draw_members, menu_tech_draw_member, LIST_TECH_TARGET,
};
use crate::menu::text_codes::MenuTextState;
use crate::menu::{
    menu_at, MenuFigure, MenuPart, MenuState, FIGURE_ALONE, FIGURE_PALETTE,
    FIGURES_CHARACTERS, LOOK_FIRST_PALETTE, PRESSED_UP, SHIFTS_THIRD,
};
use crate::system::game::{Game, PARTY};

const WEAK_MOVEMENT: u8 = 0x12;

/// `MenuTargetKeepHand`: the hand stays on the active party: beyond the last
/// it goes to the first and the other way round.
pub fn menu_target_keep_hand(state: &mut MenuState, text: &MenuTextState, host: &mut dyn TechHost) {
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

/// `MenuTargetMove`, `MenuTargetCheck`: keeps the hand on the party while a
/// target is chosen, and finds out whether the technique or item would do
/// anything for the one under it.
pub fn menu_target_move(state: &mut MenuState, text: &MenuTextState, game: &Game, host: &mut dyn TechHost) {
    if !state.heal.healing.for_all {
        menu_target_keep_hand(state, text, host);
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

/// `MenuTechCheckTarget`: while the target of a technique is chosen: whether
/// it would do something for the one under the hand, and whether its user has
/// the magic points for it.
pub fn menu_tech_check_target(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    technique_records: &[TechniqueRecord],
    host: &mut dyn TechHost,
) {
    menu_target_move(state, text, game, host);
    text.member_row = state.tech.tech_user_row;
    let _ = menu_copy_chosen_member(game, text);
    menu_tech_cost(text, &state.tech, technique_records);
    state.heal.target_has_points = text.member_copy.mp >= u16::from(text.text_cost);
    state.heal.target_can_use = state.heal.target_can_use && state.heal.target_has_points;
}

/// `MenuTargetFigure`: puts the figure of the one in the copy at a place on
/// the screen, weak when the few-hit-points look is on.
pub fn menu_target_figure(state: &mut MenuState, text: &MenuTextState, x: i16, y: i16) {
    let index = usize::from(text.member_copy.number % CHARACTERS as u8);
    if let Some(figure) = state.figures.get_mut(index) {
        figure.x = x;
        figure.y = y;
        figure.movement = if text.hit_points_look != 0 {
            WEAK_MOVEMENT
        } else {
            0
        };
        figure.once = false;
        figure.hidden = false;
    }
}

/// `MenuTechShowUser`, `MenuTechLoadUserFigure`: shows the figure of the one
/// whose techniques are listed beside the first panel, by itself.
pub fn menu_tech_show_user(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    picture: &mut Picture,
    host: &mut dyn TechHost,
) {
    text.member_row = state.tech.tech_member_row();
    let _ = menu_copy_chosen_member(game, text);
    let index = usize::from(text.member_copy.number % CHARACTERS as u8);
    let facing = state
        .figures
        .get(index)
        .map_or(0, |figure| figure.facing);
    if let Some(figure) = state.figures.get_mut(FIGURE_ALONE) {
        *figure = MenuFigure {
            there: true,
            list: FIGURES_CHARACTERS,
            number: text.member_copy.number,
            x: if text.jp { 36 } else { 28 },
            y: 56,
            facing,
            palette: FIGURE_PALETTE + FIGURE_ALONE as u8,
            ..MenuFigure::default()
        };
    }
    host.menu_figure_load(state, picture, game, FIGURE_ALONE as u8);
}

fn menu_tech_draw_targets(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    host: &mut dyn TechHost,
) {
    const COLUMN: usize = 17;
    const FIRST_ROW: usize = 33;
    const ROWS_APART: usize = 4;
    const X: i16 = 228;
    const FIRST_LINE: i16 = 88;
    const LINES_APART: i16 = 32;
    for row in 0..PARTY.min(usize::from(text.party_count)) {
        text.member_row = row as u8;
        if menu_copy_chosen_member(game, text) {
            host.menu_name_and_colour(text);
            text.letter_look = 0;
            state.base = menu_at(0, COLUMN, FIRST_ROW + row * ROWS_APART);
            host.menu_commands_run(state, text, LIST_TECH_TARGET);
            // The original asks the low-hit-point limit by the party row
            // rather than the member's own character number.
            let panel_look = text.hit_points_look;
            let limit = text.low_hit_points.get(row).copied().unwrap_or(0);
            text.hit_points_look = if limit < text.member_copy.hp {
                0
            } else {
                LOOK_FIRST_PALETTE
            };
            menu_target_figure(
                state,
                text,
                X,
                FIRST_LINE + row as i16 * LINES_APART,
            );
            text.hit_points_look = panel_look;
        }
    }
}

/// `MenuTechOpenTargets`: shows the party to choose from in place of the list,
/// and again after the technique was used.
#[allow(clippy::too_many_arguments)]
pub fn menu_tech_open_targets(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    technique_records: &[TechniqueRecord],
    host: &mut dyn TechHost,
) {
    const PANEL_ROW: usize = 3;
    const DOWN: i16 = 0xC7;
    text.member_row = state.tech.tech_member_row();
    let _ = menu_copy_chosen_member(game, text);
    menu_tech_cost(text, &state.tech, technique_records);
    let panel_column = if text.jp { 6 } else { 5 };
    let at = menu_at(0, panel_column, PANEL_ROW);
    menu_tech_draw_member(state, text, host, at);
    menu_shift_columns(
        state,
        SHIFTS_THIRD,
        false,
        TECH_TARGET_COLUMN as u8,
        TECH_TARGET_COLUMNS as u8,
        SHOW_1,
        DOWN,
    );
    menu_tech_draw_targets(state, text, game, host);
    state.heal.target_can_use = false;
    crate::menu::menu_show(state, MenuPart::Layer1Targets, text.jp);
    crate::menu::menu_show(state, MenuPart::Layer1Second, text.jp);
}

const _: () = {
    let _ = (menu_copy_member, menu_tech_draw_members, LOOK_FIRST_PALETTE, TECH_TARGET_PLACES, TECH_MEMBER_PLACES);
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::items::TECHNIQUES;
    use crate::menu::text_codes::MenuTextState;
    use crate::menu::MenuState;
    use crate::video::picture::VideoResources;

    struct Host {
        commands: Vec<usize>,
        sounds: usize,
        loaded: Vec<u8>,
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
        fn menu_cursor_sound(&mut self, _state: &mut MenuState) {
            self.sounds += 1;
        }
        fn menu_name_and_colour(&mut self, text: &mut MenuTextState) {
            crate::menu::equip_drawing::menu_name_and_colour(text);
        }
        fn menu_characters_hide(&mut self, _state: &mut MenuState) {}
        fn menu_figure_load(&mut self, _state: &mut MenuState, _picture: &mut Picture, _game: &Game, slot: u8) {
            self.loaded.push(slot);
        }
        fn menu_figures_task_start(&mut self, _state: &mut MenuState) {}
        fn menu_figure_colours(&mut self, _state: &mut MenuState, _picture: &mut Picture, _game: &Game) {}
        fn menu_mark_worn_accessories(&mut self, _state: &MenuState, _game: &mut Game) {}
        fn menu_start_scroll_bar(&mut self, _state: &mut MenuState) {}
        fn menu_page_list(&mut self, _state: &mut MenuState) -> bool {
            false
        }
    }

    #[test]
    fn target_hand_check_figure_and_open_targets_work() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut game = Game::default();
        let mut picture = Picture::new();
        let mut text = MenuTextState {
            party_count: 2,
            member_list: [0, 1, 0, 0, 0, 0, 0, 0, 0, 0],
            ..MenuTextState::default()
        };
        state.heal.target_first_row = 2;
        state.heal.target_row = 0;
        state.cursor.menu_cursor = 2;
        state.cursor.pressed_directions = PRESSED_UP;
        state.heal.healing.for_all = false;
        state.heal.healing.hp = true;
        game.characters[0].hp = 5;
        game.characters[0].hp_most_with_gear = 10;
        let mut host = Host {
            commands: Vec::new(),
            sounds: 0,
            loaded: Vec::new(),
        };
        menu_target_move(&mut state, &text, &game, &mut host);
        assert_eq!(state.heal.target_row, 0);
        assert!(state.heal.target_can_use);
        state.cursor.menu_cursor = 2;
        state.cursor.pressed_directions = 0;
        menu_target_keep_hand(&mut state, &text, &mut host);
        assert_eq!(state.heal.target_row, 0);
        text.member_copy.number = 2;
        text.hit_points_look = 1;
        menu_target_figure(&mut state, &text, 10, 20);
        assert_eq!(state.figures[2].movement, WEAK_MOVEMENT);
        assert_eq!(state.figures[2].x, 10);
        state.tech.tech_member_cursor = 0;
        state.tech.tech_user_row = 0;
        menu_tech_show_user(&mut state, &mut text, &game, &mut picture, &mut host);
        assert!(state.figures[FIGURE_ALONE].there);
        assert_eq!(host.loaded, vec![8]);
        menu_tech_open_targets(
            &mut state,
            &mut text,
            &game,
            &[TechniqueRecord::default(); TECHNIQUES],
            &mut host,
        );
        assert!(host.commands.contains(&LIST_TECH_TARGET));
        let _ = (menu_copy_member, menu_tech_draw_members, LOOK_FIRST_PALETTE);

        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut game = Game::default();
        let mut text = MenuTextState {
            party_count: 1,
            member_list: [1, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            low_hit_points: [10, 0, 0, 0, 0, 0, 0],
            ..MenuTextState::default()
        };
        game.characters[1].number = 1;
        game.characters[1].hp = 10;
        let mut host = Host {
            commands: Vec::new(),
            sounds: 0,
            loaded: Vec::new(),
        };
        menu_tech_draw_targets(&mut state, &mut text, &game, &mut host);
        // Row 0 uses character 0's limit (10), so character 1 with 10 HP is
        // on the knees even though his own limit (low_hit_points[1] = 0) says
        // he is well.
        assert_eq!(state.figures[1].movement, WEAK_MOVEMENT);
    }
}
