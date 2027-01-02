//! `settings_choices.c`: the settings themselves: what each line of the
//! settings screen changes, and how the choices are shown.

use crate::video::picture::VideoResources;
use crate::data::tables::CHARACTERS;
use crate::data::tables::menus::HandPlace;
use crate::menu::button_setting::{
    menu_buttons_show, PAD_ACTIONS, PLACE_FIRST_BUTTON, PLACE_LAST_BUTTON,
};
use crate::menu::settings_screen::{
    menu_settings_hand, SettingsHost, PLACE_BATTLE_MODE, PLACE_BATTLE_SPEED,
    PLACE_COMMAND_CURSOR, PLACE_FIRST_GAUGE, PLACE_GAUGE, PLACE_HELP_WINDOW,
    PLACE_LAST_GAUGE, PLACE_LIST_CURSORS, PLACE_MENU_CURSOR, PLACE_MESSAGE_SPEED,
    PLACE_OWN_BUTTONS, PLACE_SOUND, PLACE_SPEEDS, PLACE_WINDOW_COLOUR,
    SETTINGS_STEP_BUTTONS, SETTINGS_STEP_GAUGE,
};
use crate::menu::text_codes::MenuTextState;
use crate::menu::tile_blocks::menu_text_line_attributes;
use crate::menu::{
    menu_at, menu_cell, menu_show, MenuPart, MenuState, LOOK_FIRST_PALETTE, MENU_CONFIRM,
    MENU_CANCEL, MENU_ROW, PRESSED_LEFT, PRESSED_RIGHT,
};
use crate::system::game::{Game, Settings};
use crate::video::lines::Cell;
use crate::video::picture::Picture;

const CHOICES: u8 = 8;
const DULL_CHOICE: u8 = 3 * LOOK_FIRST_PALETTE;
const SIGN_COLUMNS: usize = 28;
const SIGN_ROW: usize = 2;
const SHOP_SPEEDS: u8 = PLACE_SPEEDS;

fn switched(buttons: u8, setting: &mut bool) -> bool {
    if buttons & MENU_CONFIRM == 0 {
        return false;
    }
    *setting = !*setting;
    true
}

fn go_to(state: &mut MenuState, line: u8) {
    state.cursor.menu_cursor = line;
    state.settings.settings_line = line;
}

fn menu_setting_stereo(
    state: &mut MenuState,
    game: &mut Game,
    host: &mut dyn SettingsHost,
) {
    let mut mono = game.settings.mono;
    if switched(state.cursor.menu_buttons, &mut mono) {
        game.settings.mono = mono;
        host.menu_sound_mono(state, mono);
    }
}

fn menu_setting_gauge(state: &mut MenuState, game: &Game) {
    if state.cursor.menu_buttons & MENU_CONFIRM != 0 {
        state.cursor.menu_cursor =
            PLACE_FIRST_GAUGE + game.settings.gauge_form;
        state.settings.gauge_chosen = true;
        state.menu_step = SETTINGS_STEP_GAUGE;
        menu_settings_hand(state, PLACE_FIRST_GAUGE, PLACE_LAST_GAUGE);
    }
}

fn menu_setting_speeds(state: &mut MenuState) {
    if state.cursor.menu_buttons & MENU_CONFIRM != 0 {
        go_to(state, PLACE_BATTLE_SPEED);
        state.settings.speed_chosen = true;
        menu_settings_hand(state, PLACE_BATTLE_SPEED, PLACE_MESSAGE_SPEED);
    }
}

fn menu_setting_one_of_eight(
    state: &mut MenuState,
    host: &mut dyn SettingsHost,
    setting: &mut u8,
) -> bool {
    if state.cursor.pressed_directions & (PRESSED_RIGHT | PRESSED_LEFT) == 0 {
        return false;
    }
    let delta = if state.cursor.pressed_directions & PRESSED_RIGHT != 0 {
        1
    } else {
        CHOICES - 1
    };
    *setting = (*setting + delta) % CHOICES;
    host.menu_cursor_sound(state);
    true
}

fn change_speed(
    state: &mut MenuState,
    game: &mut Game,
    host: &mut dyn SettingsHost,
    battle: bool,
) {
    let mut speed = if battle {
        game.settings.battle_speed
    } else {
        game.settings.message_speed
    };
    if menu_setting_one_of_eight(state, host, &mut speed) {
        if battle {
            game.settings.battle_speed = speed;
        } else {
            game.settings.message_speed = speed;
        }
        menu_settings_mark_numbers(state, game);
    }
    if state.cursor.menu_buttons & (MENU_CONFIRM | MENU_CANCEL) != 0 {
        go_to(state, PLACE_SPEEDS);
        state.settings.speed_chosen = false;
        menu_settings_hand(state, PLACE_SOUND, PLACE_HELP_WINDOW);
    }
    let _ = SHOP_SPEEDS;
}

fn menu_setting_buttons(
    state: &mut MenuState,
    text: &MenuTextState,
    game: &mut Game,
    can_change: bool,
) {
    let mut to_buttons = false;
    let mut own = game.settings.own_buttons;
    if switched(state.cursor.menu_buttons, &mut own) {
        game.settings.own_buttons = own;
        to_buttons = own;
    } else if state.cursor.cursor_before == PLACE_OWN_BUTTONS
        && state.cursor.pressed_directions & PRESSED_RIGHT != 0
    {
        to_buttons = own;
        if !to_buttons {
            go_to(state, PLACE_COMMAND_CURSOR);
        }
    }
    if to_buttons {
        state.cursor.menu_cursor = PLACE_FIRST_BUTTON;
        state.menu_step = SETTINGS_STEP_BUTTONS;
        menu_settings_hand(state, PLACE_FIRST_BUTTON, PLACE_LAST_BUTTON);
        state.settings.new_layout = game.settings.own_layout;
    }
    menu_buttons_show(state, text, game, can_change);
}

fn choose_colour(state: &mut MenuState, chosen: bool) {
    const COLOURS_X: u8 = 0x88;
    const COLOURS_Y: u8 = 0x37;
    const LINE_X: u8 = 0x38;
    const LINE_Y: u8 = 0x3B;
    state.settings.colour_chosen = chosen;
    if let Some(place) = state.hand_places.get_mut(usize::from(PLACE_WINDOW_COLOUR)) {
        place.x = if chosen { COLOURS_X } else { LINE_X };
        place.y = if chosen { COLOURS_Y } else { LINE_Y };
    }
}

fn menu_setting_window_colour(
    state: &mut MenuState,
    text: &MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    host: &mut dyn SettingsHost,
) {
    if state.settings.colour_chosen {
        let mut design = game.settings.window_design;
        if menu_setting_one_of_eight(state, host, &mut design) {
            game.settings.window_design = design;
            menu_settings_mark_numbers(state, game);
            host.menu_settings_load_window(state, text, game, resources, picture);
        }
    }
    if state.cursor.menu_buttons & (MENU_CONFIRM | MENU_CANCEL) != 0 {
        let chosen = !state.settings.colour_chosen;
        choose_colour(state, chosen);
        host.menu_cursor_sound(state);
    }
    state.cursor.cursor_stays = state.settings.colour_chosen;
}

/// `MenuSettingsLine`: lets the line that the hand is on do its work, and
/// shows all settings.
#[allow(clippy::too_many_arguments)]
pub fn menu_settings_line(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    host: &mut dyn SettingsHost,
    can_change: bool,
) {
    if state.cursor.menu_cursor == PLACE_OWN_BUTTONS && !can_change {
        state.cursor.menu_cursor = state.settings.settings_line;
    }
    if state.settings.colour_chosen && state.cursor.menu_cursor != PLACE_WINDOW_COLOUR {
        choose_colour(state, false);
    }
    if state.settings.speed_chosen
        && state.cursor.menu_cursor != PLACE_BATTLE_SPEED
        && state.cursor.menu_cursor != PLACE_MESSAGE_SPEED
    {
        state.settings.speed_chosen = false;
        menu_settings_hand(state, PLACE_SOUND, PLACE_HELP_WINDOW);
    }
    state.settings.settings_line = state.cursor.menu_cursor;
    let line = state.settings.settings_line;
    match line {
        PLACE_SOUND => menu_setting_stereo(state, game, host),
        PLACE_BATTLE_MODE => {
            let mut value = game.settings.active_mode;
            if switched(state.cursor.menu_buttons, &mut value) {
                game.settings.active_mode = value;
            }
        }
        PLACE_MENU_CURSOR => {
            let mut value = game.settings.menu_cursor_kept;
            if switched(state.cursor.menu_buttons, &mut value) {
                game.settings.menu_cursor_kept = value;
            }
        }
        PLACE_COMMAND_CURSOR => {
            let mut value = game.settings.command_cursor_kept;
            if switched(state.cursor.menu_buttons, &mut value) {
                game.settings.command_cursor_kept = value;
            }
        }
        PLACE_LIST_CURSORS => {
            let mut value = game.settings.list_cursors_kept;
            if switched(state.cursor.menu_buttons, &mut value) {
                game.settings.list_cursors_kept = value;
            }
        }
        PLACE_SPEEDS => menu_setting_speeds(state),
        PLACE_WINDOW_COLOUR => menu_setting_window_colour(state, text, game, picture, resources, host),
        PLACE_GAUGE => menu_setting_gauge(state, game),
        PLACE_OWN_BUTTONS => menu_setting_buttons(state, text, game, can_change),
        PLACE_HELP_WINDOW => {
            let mut value = game.settings.help_window;
            if switched(state.cursor.menu_buttons, &mut value) {
                game.settings.help_window = value;
            }
        }
        PLACE_BATTLE_SPEED => change_speed(state, game, host, true),
        PLACE_MESSAGE_SPEED => change_speed(state, game, host, false),
        _ => {}
    }
    menu_settings_explain(state, text, game, host);
    menu_settings_mark(state, game, can_change, text.jp);
    menu_show(state, MenuPart::Layer1Text, text.jp);
    if state.cursor.menu_buttons & MENU_CONFIRM != 0 {
        host.menu_cursor_sound(state);
    }
}

fn picture_put(state: &mut MenuState, at: u16, tile: u16, look: u8) {
    for (offset, add) in [
        (0u16, 0u16),
        (1, 1),
        (MENU_ROW as u16, 2),
        (MENU_ROW as u16 + 1, 3),
    ] {
        if let Some(cell) = state.cell_mut(at.wrapping_add(offset)) {
            *cell = menu_cell(tile + add, look);
        }
    }
}

/// `MenuSettingsMark`: draws the mark at each line of the screen that says
/// whether it is on.
pub fn menu_settings_mark(state: &mut MenuState, game: &Game, can_change: bool, jp: bool) {
    const LOOK: u8 = 5 * LOOK_FIRST_PALETTE;
    const TILES: u16 = 4;
    const LEFT: usize = 5;
    const RIGHT: usize = 11;
    const FIRST_ROW: usize = 3;
    const ROWS: usize = 4;
    const LINES: usize = 5;
    let settings = &game.settings;
    let on = [
        !settings.mono,
        settings.active_mode,
        settings.menu_cursor_kept,
        settings.command_cursor_kept,
        settings.list_cursors_kept,
        state.settings.speed_chosen,
        state.settings.colour_chosen,
        state.settings.gauge_chosen,
        settings.own_buttons,
        settings.help_window,
    ];
    for (line, &is_on) in on.iter().enumerate() {
        let row = FIRST_ROW + (line % LINES) * ROWS;
        if line != usize::from(PLACE_OWN_BUTTONS) || can_change {
            let base = if jp { 0x110 } else { 0x130 };
            picture_put(
                state,
                menu_at(0, if line < LINES { LEFT } else { RIGHT }, row),
                base + if is_on { TILES } else { 0 },
                LOOK,
            );
        }
    }
}

fn menu_settings_mark_one_of_eight(state: &mut MenuState, row: usize, choice: u8) {
    const COLUMN: usize = 19;
    menu_text_line_attributes(state, menu_at(0, COLUMN, row), CHOICES, DULL_CHOICE);
    menu_text_line_attributes(
        state,
        menu_at(0, COLUMN + usize::from(choice % CHOICES), row),
        1,
        0,
    );
}

/// `MenuSettingsMarkNumbers`: marks the chosen one of eight at the gauge's
/// speed, the messages' speed and the window colour.
pub fn menu_settings_mark_numbers(state: &mut MenuState, game: &Game) {
    const BATTLE_ROW: usize = 2;
    const MESSAGE_ROW: usize = 5;
    const COLOUR_ROW: usize = 7;
    menu_settings_mark_one_of_eight(state, BATTLE_ROW, game.settings.battle_speed);
    menu_settings_mark_one_of_eight(state, MESSAGE_ROW, game.settings.message_speed);
    menu_settings_mark_one_of_eight(state, COLOUR_ROW, game.settings.window_design);
}

/// `MenuSettingsMarkGauge`: marks how the battle gauge is set.
pub fn menu_settings_mark_gauge(state: &mut MenuState, game: &Game, jp: bool) {
    const ROW: usize = 9;
    const LETTERS: u8 = 3;
    let column = if jp { 19 } else { 18 };
    menu_text_line_attributes(
        state,
        menu_at(0, column, ROW),
        if jp { 8 } else { 9 },
        DULL_CHOICE,
    );
    menu_text_line_attributes(
        state,
        menu_at(
            0,
            column + usize::from(game.settings.gauge_form) * usize::from(LETTERS),
            ROW,
        ),
        LETTERS,
        0,
    );
}

fn choice_of_line(settings: &Settings, settings_line: u8) -> u8 {
    match settings_line {
        PLACE_SOUND => u8::from(settings.mono),
        PLACE_BATTLE_MODE => u8::from(settings.active_mode),
        PLACE_MENU_CURSOR => u8::from(settings.menu_cursor_kept),
        PLACE_COMMAND_CURSOR => u8::from(settings.command_cursor_kept),
        PLACE_LIST_CURSORS => u8::from(settings.list_cursors_kept),
        PLACE_WINDOW_COLOUR => settings.window_design,
        PLACE_GAUGE => settings.gauge_form,
        PLACE_OWN_BUTTONS => u8::from(settings.own_buttons),
        PLACE_HELP_WINDOW => u8::from(settings.help_window),
        PLACE_BATTLE_SPEED => settings.battle_speed,
        PLACE_MESSAGE_SPEED => settings.message_speed,
        _ => 0,
    }
}

/// `MenuSettingsExplain`: shows what the line under the hand is about.
pub fn menu_settings_explain(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    host: &mut dyn SettingsHost,
) {
    const COLUMN: usize = 3;
    const ROW: usize = 25;
    const LINES: usize = 12;
    const PLAIN: u8 = 5 * LOOK_FIRST_PALETTE;
    const OTHER: u8 = 6 * LOOK_FIRST_PALETTE;
    const PICTURES_ENGLISH: [u16; LINES] = [
        0x13C, 0x144, 0x158, 0x15C, 0x160, 0x138, 0x148, 0x154, 0x14C, 0x140, 0x138, 0x138,
    ];
    const PICTURES_JAPANESE: [u16; LINES] = [
        0x11C, 0x124, 0x138, 0x13C, 0x140, 0x118, 0x128, 0x134, 0x12C, 0x120, 0x118, 0x118,
    ];
    const FIRST_TEXTS: [u8; LINES] = [
        0x28, 0x18, 0x0C, 0x1C, 0x0C, 0x1E, 0x0E, 0x1F, 0x16, 0x1A, 0x20, 0x2A,
    ];
    let line = usize::from(state.settings.settings_line).min(LINES - 1);
    let tile = if text.jp {
        PICTURES_JAPANESE[line]
    } else {
        PICTURES_ENGLISH[line]
    };
    let look = if state.settings.settings_line == PLACE_LIST_CURSORS {
        OTHER
    } else {
        PLAIN
    };
    picture_put(state, menu_at(0, COLUMN, ROW), tile, look);
    state.help.setting_name_text = state.settings.settings_line;
    state.help.setting_choice_text = FIRST_TEXTS[line]
        + choice_of_line(&game.settings, state.settings.settings_line);
    host.menu_setting_text_show(state, text);
}

/// `MenuSettingsLoadWindow`: loads the tiles and the colours of the windows
/// for the chosen window colour.
pub fn menu_settings_load_window(
    resources: &mut crate::video::picture::VideoResources,
    menu_tiles: crate::video::picture::TileSetId,
    picture: &mut crate::video::picture::Picture,
    window_colours: &[[u16; 8]],
    design: u8,
) {
    const WINDOW_DESIGNS: u8 = 8;
    let design = design % WINDOW_DESIGNS;
    let source = 0x300u32 + u32::from(design) * 20;
    if let Some(tile_set) = resources.tile_set(menu_tiles) {
        let tiles: Vec<crate::video::lines::Tile> = (0..20)
            .filter_map(|n| tile_set.tiles.get((source + n) as usize).copied())
            .collect();
        resources.tiles_write(menu_tiles, u32::from(crate::menu::TILES_WINDOW), &tiles);
    }
    crate::menu::window_commands::menu_window_design_colours(picture, window_colours, design, 0);
    let _ = (SIGN_COLUMNS, SIGN_ROW, CHARACTERS, PAD_ACTIONS, HandPlace::default, Cell::default);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::settings_screen::SettingsHost;
    use crate::menu::text_codes::MenuTextState;
    use crate::menu::MenuState;
    use crate::video::picture::VideoResources;

    struct Host {
        sounds: Vec<bool>,
        texts: usize,
        loads: usize,
    }
    impl SettingsHost for Host {
        fn menu_commands_run(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _list: usize) {}
        fn menu_read_buttons(&mut self, _state: &mut MenuState) {}
        fn menu_cursor_sound(&mut self, _state: &mut MenuState) {}
        fn menu_back_to_main(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _game: &mut Game, _picture: &mut Picture) {}
        fn menu_setting_text_show(&mut self, _state: &mut MenuState, _text: &mut MenuTextState) {
            self.texts += 1;
        }
        fn menu_settings_load_window(&mut self, _state: &mut MenuState, _text: &MenuTextState, _game: &Game, _resources: &mut VideoResources, _picture: &mut Picture) {
            self.loads += 1;
        }
        fn menu_sound_mono(&mut self, _state: &mut MenuState, mono: bool) {
            self.sounds.push(mono);
        }
    }

    #[test]
    fn settings_marks_explain_and_line_changes_work() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut text = MenuTextState::default();
        let mut game = Game::default();
        let mut host = Host {
            sounds: Vec::new(),
            texts: 0,
            loads: 0,
        };
        menu_settings_mark_numbers(&mut state, &game);
        menu_settings_mark_gauge(&mut state, &game, false);
        menu_settings_mark(&mut state, &game, true, false);
        state.settings.settings_line = PLACE_SOUND;
        state.cursor.menu_cursor = PLACE_SOUND;
        state.cursor.menu_buttons = MENU_CONFIRM;
        menu_settings_line(&mut state, &mut text, &mut game, &mut Picture::new(), &mut VideoResources::new(), &mut host, true);
        assert!(game.settings.mono);
        assert_eq!(host.sounds, vec![true]);
        assert_eq!(host.texts, 1);
        state.settings.settings_line = PLACE_WINDOW_COLOUR;
        state.cursor.menu_cursor = PLACE_WINDOW_COLOUR;
        state.settings.colour_chosen = true;
        state.cursor.menu_buttons = 0;
        state.cursor.pressed_directions = PRESSED_RIGHT;
        let before = game.settings.window_design;
        menu_settings_line(&mut state, &mut text, &mut game, &mut Picture::new(), &mut VideoResources::new(), &mut host, true);
        assert_eq!(game.settings.window_design, (before + 1) % 8);
        assert_eq!(host.loads, 1);
    }
}
